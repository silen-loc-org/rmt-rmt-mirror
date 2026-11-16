interface Named { fun name(): String }

class A {
    override fun toString(): String = "a"
    override fun hashCode(): Int = 1
    override fun equals(other: Any?): Boolean = false
}

class B : Named {
    override fun name(): String = "b"
}

class C : Runnable {
    override fun run() {}
}

fun main() {
    println(A())
    println(B().name())
}
