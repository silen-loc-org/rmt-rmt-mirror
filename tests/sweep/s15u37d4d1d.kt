// An anonymous object of a local class that captures locals passes them to the superclass constructor
// (row 15u37d4d1d), and a local class of a lambda body captures locals of the function (row 15u37d4e1a).
// An object of such a class in a lambda is refused (row 15u37d4e1c), so it is not in this program.
fun plain(): Int {
    val k = 2
    val g = { 3 }
    open class A(val n: Int) {
        fun h() = k + g()
    }
    val o = object : A(1) {}
    return o.h() * 10 + o.n
}

fun ownMember(): Int {
    val k = 2
    val g = { 3 }
    open class A(val n: Int) {
        fun h() = k + g()
    }
    val m = 10
    val o = object : A(1) {
        fun q() = m + 1
    }
    return o.h() + o.q() + o.n
}

fun liftedArgument(): Int {
    val k = 2
    val g = { 3 }
    open class A(val n: Int) {
        fun h() = k + g()
    }
    val o = object : A(k + 1) {}
    return o.h() * 100 + o.n
}

fun abstractSuper(): Int {
    val k = 2
    val g = { 3 }
    abstract class A(val n: Int) {
        abstract fun f(): Int
        fun h() = k + g()
    }
    val o = object : A(1) {
        override fun f() = 9
    }
    return o.h() + o.f()
}

fun readArgument(): Int {
    val k = 7
    val g = { 4 }
    open class A(val n: Int) {
        fun h() = k * g()
    }
    val o = object : A(k) {}
    return o.h() + o.n
}

fun lambdaLocal(): Int {
    val k = 5
    val f = { class C(val n: Int) { fun g(): Int = n + k }; C(1).g() }
    val lam = { val a = 1; class C(val n: Int) { fun g(): Int = n + k + a }; C(1).g() }
    val r = run { class C(val n: Int) { fun g(): Int = n * k }; C(3).g() }
    return f() + lam() + r
}

fun main() {
    println(plain())
    println(ownMember())
    println(liftedArgument())
    println(abstractSuper())
    println(readArgument())
    println(lambdaLocal())
}
