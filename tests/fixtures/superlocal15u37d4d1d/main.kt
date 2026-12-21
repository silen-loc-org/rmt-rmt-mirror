// An anonymous object whose superclass is a local class that captures locals (row 15u37d4d1d): the object
// captures them too and passes them to the superclass constructor first, then its own arguments (derived from
// kotlinc output, probes `k1`, `k2`, `k3`, `k4`, `k5`). Its own members' captures come after them.
fun plain() {
    val k = 2
    val g = { 3 }
    open class A(val n: Int) {
        fun h() = k + g()
    }
    val o = object : A(1) {}
    println(o.h())
    println(o.n)
}

fun ownMember() {
    val k = 2
    val g = { 3 }
    open class A(val n: Int) {
        fun h() = k + g()
    }
    val m = 10
    val o = object : A(1) {
        fun q() = m + 1
    }
    println(o.h())
    println(o.q())
    println(o.n)
}

fun liftedArgument() {
    val k = 2
    val g = { 3 }
    open class A(val n: Int) {
        fun h() = k + g()
    }
    val o = object : A(k + 1) {}
    println(o.h())
    println(o.n)
}

fun abstractSuper() {
    val k = 2
    val g = { 3 }
    abstract class A(val n: Int) {
        abstract fun f(): Int
        fun h() = k + g()
    }
    val o = object : A(1) {
        override fun f() = 9
    }
    println(o.h())
    println(o.f())
}

fun readArgument() {
    val k = 2
    val g = { 3 }
    open class A(val n: Int) {
        fun h() = k + g()
    }
    val o = object : A(k) {}
    println(o.h())
    println(o.n)
}

fun main() {
    plain()
    ownMember()
    liftedArgument()
    abstractSuper()
    readArgument()
}
