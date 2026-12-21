// The `InnerClasses` order of local classes of lambdas with function-level local classes and an inline lambda's
// class (kotlinc lists the lambda classes first, then the function's, then the inline one), and an anonymous
// object that takes the function's number before an anonymous lambda's class (`MainKt$main$3$R`).
fun main() {
    class T(val n: Int)
    val g = { class G(val n: Int); G(1).n }
    run { class L(val n: Int); println(L(3).n) }
    println(T(2).n + g())
    println(object { val v = 1 }.v)
    println(run { class R(val n: Int); R(3).n })
}
