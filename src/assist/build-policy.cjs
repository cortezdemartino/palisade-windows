'use strict';
// Production Assist is on at the owner's instruction (2026-12-08), ahead of review and
// physical qualification: the packaged app runs the native endpoint with capture, and the
// signed helper pins the production issuer. Qualification builds keep their own profile.
const { qualification } = require('./qualification.cjs');
module.exports = Object.freeze({ captureEnabled: false, nativeEndpointEnabled: true, nativeCapture: true,
  productionAssist: qualification === null, qualification });
