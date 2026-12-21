// An anonymous object of a local `open` class and of a local `abstract` class (rows 15u37d4d1c, 15u37d4d1a):
// the object's metadata names the local superclass plainly, and the facade lists it. A local class that
// captures a local is not extended by an anonymous object (row 15u37d4d1d, refused).
fun main() {
    open class O(val n: Int) { open fun f(): Int = n + 1 }
    val x = object : O(2) { override fun f() = 9 }
    println(x.f())
    val gl = { open class P(val n: Int) { open fun f(): Int = n * 3 }; val q = object : P(4) { override fun f() = 7 }; q.f() }
    println(gl())
    abstract class A(val k: Int) { abstract fun g(): Int; fun h() = k + g() }
    val c = object : A(1) { override fun g() = 5 }
    println(c.h())
    val s = "s"
    println(object : A(2) { override fun g() = s.length + 6 }.h())
}
