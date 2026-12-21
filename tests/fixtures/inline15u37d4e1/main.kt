// A local class in the body of an inline lambda (`run`, `forEach`): kotlinc names it after the function and
// the lambda's number (`MainKt$main$1$L`, `MainKt$main$2$F`), with an `if` block inside a lambda (`$3$Big`).
fun main() {
    run { class L(val n: Int) { fun next(): Int = n + 1 }; println(L(3).next()) }
    listOf(1, 2).forEach { class F(val n: Int); println(F(it).n) }
    listOf(1, 2).forEach {
        if (it > 1) {
            class Big(val n: Int) { fun show(): Int = n * 10 }
            println(Big(it).show())
        }
    }
}
