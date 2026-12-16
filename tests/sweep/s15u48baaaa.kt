class A(val m: Int) {
    constructor(s: String) : this(s.length) {
        s.also { println("second $it") }
        println(s)
    }
    init {
        m.also { println("init $it") }
        println(m)
    }
}

class B(val n: Int) {
    init {
        n.also { println("binit $it") }
    }
    constructor(s: String) : this(s.length) {
        s.also { println("bsecond $it") }
    }
}

fun main() {
    A("ab")
    A(3)
    B(4)
    B("abc")
}
