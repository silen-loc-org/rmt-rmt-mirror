// A local class of a lambda body that captures a local of the function, or of the lambda (row 15u37d4e1a):
// the class is constructed in its lambda, and the lambda captures the locals it passes (derived from kotlinc
// output, probes `l1`, `l6`, `l7`). An object of such a class in a lambda is refused (row 15u37d4e1c).
fun main() {
    val k = 5
    val f = { class C(val n: Int) { fun g(): Int = n + k }; C(1).g() }
    println(f())
    val lam = { val a = 1; class C(val n: Int) { fun g(): Int = n + k + a }; C(1).g() }
    println(lam())
    println(run { class C(val n: Int) { fun g(): Int = n + k }; C(1).g() })
}
