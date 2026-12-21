// An anonymous object of a local `open` class, in a function and in a lambda body (row 15u37d4d1c). Its
// metadata supertype is the plain local name `MainKt$main$O`, and the facade lists `O` in its `InnerClasses`
// (derived from kotlinc output, probe `openobj`).
fun main() {
    open class O(val n: Int) { open fun f(): Int = n + 1 }
    val x = object : O(2) { override fun f() = 9 }
    println(x.f())
    val a = object : O(3) {}
    println(a.f())
    val g = { open class P(val n: Int) { open fun f(): Int = n * 3 }; val q = object : P(4) { override fun f() = 7 }; q.f() }
    println(g())
}
