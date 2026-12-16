class A(val m: Int) {
    init {
        m.also { println(it) }
    }
    constructor(s: String) : this(s.length) {
        s.also { println(it) }
    }
    init {
        m.also { println(it + 1) }
        println(m)
    }
}

fun main() {
    A("ab")
    A(3)
}
