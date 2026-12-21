// Anonymous objects in lambda bodies (row 15u37d4e1c): an object whose superclass captures a local of the function, in a
// lambda and in a nested lambda, and an object of a local class of the same lambda, run on the JVM.
fun main() {
    val k = 4
    val g = { 3 }
    val f = { open class C(val n: Int) { fun h(): Int = n + k + g() }; val o = object : C(2) { fun z(): Int = k * 2 }; o.h() + o.z() }
    println(f())
    val e = { val d = { open class Op(val n: Int) { open fun t(): Int = n + k }; val o = object : Op(2) { override fun t(): Int = 9 }; o.t() + 1 }; d() }
    println(e())
    val q = { class D(val n: Int) { fun t(): Int = n * k }; val p = object : Any() { fun u(): Int = k + 1 }; D(2).t() + p.u() }
    println(q())
}
