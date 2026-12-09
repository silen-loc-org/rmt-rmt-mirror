// Row 15r44h2: a multi-line `run` whose body ends with an assignment of a local (its `nop` is on the
// lambda's `}` line, the call's line gets a second `nop`). Row 15r44c6: an assignment `x = x + c` in a
// single-line `run`.
fun multi(): Int {
    var x = 1
    run {
        x = x + 2
    }
    return x
}

fun multiUnit(): Int {
    var x = 10
    run {
        x = x * 3
    }
    return x
}

fun single(): Int {
    var x = 1
    run { x = x + 2 }
    return x
}

fun main() {
    println(multi())
    println(multiUnit())
    println(single())
    fieldMain()
}

// Row 15r44a1b: a public instance field of a Java class (`java.awt.Point.x`) is incremented with `getfield` and
// `putfield`, as a statement, a prefix and a postfix value, and inside a subclass.
class Q : java.awt.Point(3, 4) {
    fun inc() { x++ }
    fun dec(): Int = --y
}

fun field(p: java.awt.Point): Int {
    p.x++
    val v = p.y++
    return v + ++p.x
}

fun fieldMain() {
    val p = java.awt.Point(1, 2)
    println(field(p))
    println(p.x)
    println(p.y)
    val q = Q()
    q.inc()
    println(q.dec())
}
