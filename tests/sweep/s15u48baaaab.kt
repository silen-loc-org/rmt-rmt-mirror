class A(val m: Int) {
    init {
        m.also { println("init1 $it") }
    }
    constructor(s: String) : this(s.length) {
        s.also { println("second $it") }
    }
    init {
        m.also { println("init2 $it") }
        println(m)
    }
}

class B(val n: Int) {
    constructor(s: String) : this(s.length) {
        s.also { println("bsecond $it") }
    }
    val p = n.also { println("prop $it") }
    init {
        n.also { println("binit $it") }
    }
    constructor() : this(7) {
        println("bthird")
    }
}

class C(val k: Int) {
    val q = k.also { println("cprop $it") }
    constructor(s: String, t: Int) : this(s.length + t) {
        s.also { println("csecond $it") }
    }
    init {
        k.also { println("cinit $it") }
    }
}

fun main() {
    A("ab")
    A(3)
    B("abc")
    B()
    B(4)
    C("xy", 1)
    C(5)
}
