// Safe-call increments and decrements of an Int or Long property (row 15r44a2a): statements, values, prefix forms,
// branches, a while body, a property receiver and a call receiver; a null receiver stores nothing.
class C {
    var n = 1
    var m = 2L
}

class H {
    var c: C? = C()
}

fun make(): C? = C()

fun statements(c: C?) {
    c?.n++
    c?.n--
    ++c?.n
    --c?.n
    c?.m++
    c?.m--
}

fun values(c: C?): String {
    val a = c?.n++
    val b = ++c?.n
    val d = c?.n--
    val e = --c?.m
    val f = c?.m++
    return "$a $b $d $e $f"
}

fun printed(c: C?) {
    println(c?.n++)
    println(++c?.m)
}

fun branches(c: C?, flag: Boolean) {
    if (flag) c?.n++
    if (flag) c?.n-- else c?.n++
    var i = 0
    while (i < 3) {
        c?.n++
        i++
    }
}

fun receivers(h: H) {
    h.c?.n++
    make()?.n++
    println(make()?.n--)
}

fun show(c: C?) = if (c == null) "null" else "${c.n} ${c.m}"

fun main() {
    val c = C()
    statements(c)
    statements(null)
    println(values(c))
    println(values(null))
    printed(c)
    printed(null)
    branches(c, true)
    branches(null, false)
    receivers(H())
    println(show(c))
    println(show(null))
}
