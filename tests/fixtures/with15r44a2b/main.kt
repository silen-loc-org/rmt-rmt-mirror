class C { var n = 0 }
fun w1(c: C) {
    with(c) {
        n = 1
        println(n)
    }
}
fun w2(c: C) {
    run {
        c.n = 2
        println(c.n)
    }
}
fun w3(c: C) {
    c.apply {
        n = 3
        println(n)
    }
}
fun w4(c: C) {
    with(c) {
        println(n)
    }
}


fun a2bMain() {
    val c = C()
    with(c) {
        n = 1
        println(n)
    }
}

fun main() { w1(C()); w2(C()); w3(C()); w4(C()); a2bMain() }
