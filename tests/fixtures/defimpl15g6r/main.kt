interface A {
    fun f(x: Int): Int = x + 1
    fun h(): String
}

interface B : A {
    fun g(): Int = 2
}

interface C : B {
    override fun h(): String = "c"
}

interface D : B

class Impl : C, D {
    override fun h(): String = "i"
}

fun main() {
    println(Impl().f(1))
    println(Impl().g())
}
