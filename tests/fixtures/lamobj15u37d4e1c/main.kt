// An anonymous object in a lambda body (row 15u37d4e1c): the lambdas' local classes and objects are listed in
// `InnerClasses` in the order their code first uses them, and an object whose superclass captures a local of the
// function is lowered in a lambda too (probes `nc`, `l2`, `cap2`). Each object lists itself before its superclass.
fun main() {
    val k = 4
    val f = { class C(val n: Int) { fun g(): Int = n + k }; C(1).g() }
    println(f())
    val h = { open class D(val n: Int) { open fun g(): Int = n + k }; val o = object : D(2) {}; o.g() }
    println(h())
    val p = { open class E(val n: Int) { fun g(): Int = n * 3 }; val q = object : E(5) { }; q.g() }
    println(p())
    val s = { val d = { open class Op(val n: Int) { fun t(): Int = n * 3 }; val o = object : Op(2) {}; o.t() }; d() }
    println(s())
    val kk = 7
    val r = { open class Ca(val n: Int) { fun t(): Int = n + kk }; val o2 = object : Ca(1) {}; o2.t() }
    println(r())
}
