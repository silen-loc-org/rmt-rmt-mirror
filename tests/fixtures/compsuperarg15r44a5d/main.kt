open class Base(val seed: Int) {
    open fun tag(): String = "b$seed"
}

class Outer {
    companion object : Base(3) {
        var n = 2
        override fun tag(): String = "c$n$seed"
    }
}

fun main() {
    println(Outer.tag())
    Outer.n = 7
    println(Outer.n)
    println(Outer.seed)
}
