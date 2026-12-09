class C { var n = 0 }
fun p1(c: C) {
    run {
        c.n = 2
    }
}
fun p2(c: C) {
    run {
        println(1)
        println(2)
    }
}
fun p3(c: C) {
    run {
        c.n = 2
        println(c.n)
    }
}
fun p4(c: C) {
    run { println(c.n) }
}
fun p5(c: C) {
    val q = c.n
    run { println(q) }
}


fun c1(): Int {
    var d = 0
    run { d = 5 }
    return d
}
fun c2(): Int {
    var d = 0
    val g = { run { d = 5 } }
    g()
    return d
}


fun c6(): Int {
    var x = 1
    run { x = x + 2 }
    return x
}


fun main() { p1(C()); p2(C()); p3(C()); p4(C()); p5(C()); println(c1()); println(c2()); println(c6()) }
