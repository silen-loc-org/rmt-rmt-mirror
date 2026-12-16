class A(val m: Int) {
    constructor(s: String) : this(s.length) {
        s.also { println(it) }
        println(s)
    }
    init {
        m.also { println(it) }
        println(m)
    }
}

fun main() {
    A("ab")
    A(3)
}
