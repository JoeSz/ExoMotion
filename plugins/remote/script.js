// The remote control of ExoMotion. (Plain JavaScript: the page comes out of the program itself and loads nothing from elsewhere.)
( function () {
	'use strict';

	const WORDS = {
		en: { previous: 'Previous', back: '10 seconds back', toggle: 'Play or pause', forward: '10 seconds forward', next: 'Next', mute: 'Mute', position: 'Position', volume: 'Volume', audio: 'Sound', subtitles: 'Subtitles', none: 'No subtitles', full: 'Full screen', stop: 'Stop', list: 'List', code: 'Code (you see it in ExoMotion: Settings, Remote control)', connect: 'Connect', nothing: 'Nothing is open', on: 'Plays on: ', wrong: 'This code is not right.', wait: 'Too many wrong codes. Wait a minute.', gone: 'ExoMotion does not answer.' },
		de: { previous: 'Zurück', back: '10 Sekunden zurück', toggle: 'Wiedergabe oder Pause', forward: '10 Sekunden vor', next: 'Weiter', mute: 'Stumm', position: 'Position', volume: 'Lautstärke', audio: 'Ton', subtitles: 'Untertitel', none: 'Keine Untertitel', full: 'Vollbild', stop: 'Stopp', list: 'Liste', code: 'Code (steht in ExoMotion: Einstellungen, Fernbedienung)', connect: 'Verbinden', nothing: 'Nichts geöffnet', on: 'Läuft auf: ', wrong: 'Dieser Code stimmt nicht.', wait: 'Zu viele falsche Codes. Bitte eine Minute warten.', gone: 'ExoMotion antwortet nicht.' },
		hu: { previous: 'Előző', back: '10 másodperc vissza', toggle: 'Lejátszás vagy szünet', forward: '10 másodperc előre', next: 'Következő', mute: 'Némítás', position: 'Pozíció', volume: 'Hangerő', audio: 'Hang', subtitles: 'Felirat', none: 'Nincs felirat', full: 'Teljes képernyő', stop: 'Leállítás', list: 'Lista', code: 'Kód (az ExoMotionban látod: Beállítások, Távvezérlés)', connect: 'Csatlakozás', nothing: 'Nincs megnyitva semmi', on: 'Itt megy: ', wrong: 'Ez a kód nem jó.', wait: 'Túl sok hibás kód. Várj egy percet.', gone: 'Az ExoMotion nem válaszol.' },
	};
	const at = ( id ) => document.getElementById( id );
	const parts = {};
	[ 'remote', 'title', 'device', 'position', 'now', 'whole', 'toggle', 'mute', 'volume', 'loud', 'audio', 'subtitles', 'full', 'list', 'list-place', 'ask', 'code', 'note' ].forEach( ( id ) => {
		parts[ id ] = at( id );
	} );
	let words = WORDS[ navigator.language.slice( 0, 2 ) ] || WORDS.en;
	let code = '';
	let held = null;
	let seen = {};
	let timer = 0;

	// The code comes with the picture that the phone has read; behind the # it is never sent along with the address.
	try {
		code = decodeURIComponent( location.hash.slice( 1 ) ) || localStorage.getItem( 'exomotion-code' ) || '';
	} catch ( error ) {
		code = '';
	}
	if ( location.hash ) {
		history.replaceState( null, '', '/' );
	}

	function clock( seconds ) {
		const all = Math.max( 0, Math.floor( seconds ) );
		const two = ( number ) => String( number ).padStart( 2, '0' );
		const hours = Math.floor( all / 3600 );
		const rest = Math.floor( all / 60 ) % 60;
		return ( hours ? hours + ':' + two( rest ) : rest ) + ':' + two( all % 60 );
	}

	function speak() {
		document.querySelectorAll( '[data-text]' ).forEach( ( one ) => {
			one.textContent = words[ one.dataset.text ];
		} );
		document.querySelectorAll( '[data-word]' ).forEach( ( one ) => {
			one.setAttribute( 'aria-label', words[ one.dataset.word ] );
		} );
		parts.toggle.setAttribute( 'aria-label', words.toggle );
		parts.position.setAttribute( 'aria-label', words.position );
		parts.volume.setAttribute( 'aria-label', words.volume );
	}

	function note( text ) {
		parts.note.textContent = text;
		parts.note.hidden = ! text;
	}

	async function send( path, what ) {
		const wish = { headers: { 'X-Exo': '1', 'X-Exo-Code': encodeURIComponent( code ) }, cache: 'no-store' };
		if ( what ) {
			wish.method = 'POST';
			wish.body = JSON.stringify( what );
		}
		const answer = await fetch( path, wish );
		if ( answer.status === 401 || answer.status === 429 ) {
			askForCode( answer.status === 429 ? words.wait : code ? words.wrong : '' );
			return null;
		}
		if ( ! answer.ok ) {
			throw new Error( String( answer.status ) );
		}
		return what ? {} : answer.json();
	}

	function askForCode( why ) {
		clearTimeout( timer );
		timer = 0;
		parts.remote.hidden = true;
		parts.ask.hidden = false;
		note( why );
		parts.code.focus();
	}

	function choices( select, all, first ) {
		const text = JSON.stringify( [ all, first ] );
		if ( select.dataset.seen === text ) {
			return;
		}
		select.dataset.seen = text;
		select.replaceChildren();
		if ( first ) {
			select.add( new Option( first, 'no', false, ! all.some( ( one ) => one.chosen ) ) );
		}
		all.forEach( ( one ) => select.add( new Option( one.name, one.id, false, one.chosen ) ) );
		select.disabled = ! all.length;
	}

	function show( state ) {
		if ( WORDS[ state.language ] && words !== WORDS[ state.language ] ) {
			words = WORDS[ state.language ];
			document.documentElement.lang = state.language;
			speak();
		}
		parts.title.textContent = state.title || words.nothing;
		parts.device.textContent = state.device ? words.on + state.device : '';
		parts.toggle.classList.toggle( 'playing', state.playing );
		parts.mute.classList.toggle( 'muted', state.muted );
		parts.full.setAttribute( 'aria-pressed', state.full_screen );
		parts.position.disabled = ! state.duration;
		parts.position.max = Math.max( 1, Math.floor( state.duration ) );
		if ( held !== parts.position ) {
			parts.position.value = state.position;
			parts.now.textContent = clock( state.position );
		}
		parts.whole.textContent = state.duration ? clock( state.duration ) : '';
		parts.volume.max = state.volume > 100 ? 200 : 100;
		if ( held !== parts.volume ) {
			parts.volume.value = state.volume;
			parts.loud.textContent = Math.round( state.volume ) + ' %';
		}
		choices( parts.audio, state.audio, '' );
		choices( parts.subtitles, state.subtitles, words.none );
		parts[ 'list-place' ].hidden = state.list.length < 2;
		const list = JSON.stringify( state.list );
		if ( seen.list !== list ) {
			seen = { list };
			parts.list.replaceChildren( ...state.list.map( ( one ) => {
				const line = document.createElement( 'li' );
				const button = document.createElement( 'button' );
				button.textContent = one.name;
				button.addEventListener( 'click', () => press( { do: 'play', id: one.id } ) );
				line.classList.toggle( 'chosen', one.chosen );
				line.append( button );
				return line;
			} ) );
		}
	}

	async function look() {
		clearTimeout( timer );
		timer = -1;
		let next = 1000;
		try {
			const state = await send( '/state' );
			if ( ! state ) {
				return;
			}
			try {
				localStorage.setItem( 'exomotion-code', code );
			} catch ( error ) {
				// (Private windows remember nothing.)
			}
			parts.ask.hidden = true;
			parts.remote.hidden = false;
			note( '' );
			show( state );
		} catch ( error ) {
			note( words.gone );
			next = 3000;
		}
		timer = document.hidden ? 0 : setTimeout( look, next );
	}

	async function press( what ) {
		try {
			if ( await send( '/do', what ) ) {
				setTimeout( look, 150 );
			}
		} catch ( error ) {
			note( words.gone );
		}
	}

	document.querySelectorAll( '[data-do]' ).forEach( ( button ) => {
		button.addEventListener( 'click', () => {
			const what = { do: button.dataset.do };
			if ( button.dataset.value ) {
				what.value = Number( button.dataset.value );
			}
			press( what );
		} );
	} );
	[ [ parts.position, 'go-to', ( value ) => { parts.now.textContent = clock( value ); } ], [ parts.volume, 'volume', ( value ) => { parts.loud.textContent = Math.round( value ) + ' %'; } ] ].forEach( ( [ slider, order, tell ] ) => {
		slider.addEventListener( 'input', () => {
			held = slider;
			tell( Number( slider.value ) );
		} );
		slider.addEventListener( 'change', async () => {
			await press( { do: order, value: Number( slider.value ) } );
			held = null;
		} );
	} );
	parts.audio.addEventListener( 'change', () => press( { do: 'audio', id: parts.audio.value } ) );
	parts.subtitles.addEventListener( 'change', () => press( { do: 'subtitle', id: parts.subtitles.value } ) );
	parts.ask.addEventListener( 'submit', ( event ) => {
		event.preventDefault();
		code = parts.code.value.trim();
		look();
	} );
	document.addEventListener( 'visibilitychange', () => {
		if ( ! document.hidden && ! timer && parts.ask.hidden ) {
			look();
		}
	} );
	speak();
	look();
}() );
