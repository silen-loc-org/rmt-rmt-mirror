// `Char` and `Long` progressions not measured before (row 15r45c): a `downTo` on `Long` with a local and a constant
// last (`n downTo 0L`, probes g5, g9), a `Char` range with a non-constant last (`c..'z'`, probe g7), a constant `Long`
// bound (`0L until 10L`, `0L..10L`, probes w1, w3), and a `Long` range with a local last (`0L..n`, probe w2).
// Not lowered yet: a bound of another type than the progression (refused with row 15r45c).
fun longDown(n: Long) {
    for (i in n downTo 0L) print(i)
}

fun charVariable(c: Char) {
    for (x in c..'z') print(x)
}

fun longConstant() {
    for (x in 0L until 10L) print(x)
    for (x in 0L..10L) print(x)
}

fun longLocal(n: Long) {
    for (x in 0L..n) print(x)
}

fun main() {
    longDown(2L)
    charVariable('a')
    longConstant()
    longLocal(3L)
}
