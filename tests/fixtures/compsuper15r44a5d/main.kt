open class Base {
    open fun tag(): String = "b"
}

class Outer {
    companion object : Base() {
        var n = 2
        override fun tag(): String = "c$n"
    }
}

fun main() {
    println(Outer.tag())
    Outer.n = 3
    println(Outer.n)
    println(Outer.tag())
}
