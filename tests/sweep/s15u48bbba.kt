inline fun inl(f: (String) -> Unit) { f("x") }
inline fun inlInt(n: Int, f: (Int) -> Int): Int = f(n) + 1

fun String.show(p: String) = println(this + p)

fun main() {
    inl { val q = it; q.show("a") }
    inl { val q = it + "!"; val r = q.length; println(r) }
    println(inlInt(4) { val w = it * 2; w + 3 })
}
