/* Progressive enhancement only: the table is fully usable with JS disabled. */
(function () {
  'use strict';
  var table = document.getElementById('leaderboard-table');
  if (!table || !table.tBodies.length) return;
  var tbody = table.tBodies[0];
  var rows = Array.prototype.slice.call(tbody.rows);
  var search = document.getElementById('server-search');
  var sort = document.getElementById('sort-select');
  var grade = document.getElementById('grade-filter');
  var count = document.getElementById('row-count');
  var gradeOrder = { A: 1, B: 2, C: 3, D: 4, F: 5 };

  function apply() {
    var q = (search && search.value ? search.value : '').trim().toLowerCase();
    var g = grade ? grade.value : 'all';
    var mode = sort ? sort.value : 'cold-desc';
    var visible = 0;
    rows.forEach(function (row) {
      var hay = (row.getAttribute('data-search') || '').toLowerCase();
      var rg = row.getAttribute('data-grade') || '';
      var ok = (!q || hay.indexOf(q) !== -1) && (g === 'all' || rg === g);
      if (ok) visible += 1;
      row.hidden = !ok;
    });
    var ordered = rows.slice().sort(function (a, b) {
      if (mode === 'popularity') {
        return (Number(b.dataset.downloads) || 0) - (Number(a.dataset.downloads) || 0) ||
          (Number(a.dataset.rank) || 0) - (Number(b.dataset.rank) || 0);
      }
      if (mode === 'grade') {
        return ((gradeOrder[a.dataset.grade] || 9) - (gradeOrder[b.dataset.grade] || 9)) ||
          (Number(b.dataset.coldStart) || 0) - (Number(a.dataset.coldStart) || 0);
      }
      if (mode === 'cold-asc') {
        return (Number(a.dataset.coldStart) || 0) - (Number(b.dataset.coldStart) || 0);
      }
      return (Number(a.dataset.rank) || 0) - (Number(b.dataset.rank) || 0);
    });
    ordered.forEach(function (row) { tbody.appendChild(row); });
    if (count) count.textContent = 'Showing ' + visible + ' of ' + rows.length + ' servers';
  }
  [search, sort, grade].forEach(function (el) {
    if (el) el.addEventListener(el === search ? 'input' : 'change', apply);
  });
  Array.prototype.forEach.call(document.querySelectorAll('[data-copy-target]'), function (btn) {
    btn.addEventListener('click', function () {
      var target = document.querySelector(btn.getAttribute('data-copy-target'));
      if (!target || !navigator.clipboard) return;
      navigator.clipboard.writeText(target.textContent || '').then(function () {
        var old = btn.textContent;
        btn.textContent = 'Copied';
        setTimeout(function () { btn.textContent = old; }, 1400);
      }).catch(function () {});
    });
  });
})();
