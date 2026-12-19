'use strict';
// 화면의 말. 앱의 모든 문구는 L('한글', 'English')처럼 두 말을 나란히 적는다. 한쪽이 빠지면 시험(both_languages)이 실패한다.
const LANG = localStorage.lang || (/^ko/i.test(navigator.language) ? 'ko' : 'en');
const EN = LANG === 'en';
const L = (ko, en) => EN ? en : ko;
/** 영어의 개수: 1 file, 2 files */
const some = (n, one, many = one + 's') => n.toLocaleString('en-US') + ' ' + (n === 1 ? one : many);
document.documentElement.lang = LANG;
