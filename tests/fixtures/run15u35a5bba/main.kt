// Inline run and let returning a literal, or an if of literals, then an elvis, a safe call or a `!!` on the val: kotlinc
// folds the null tests to the stored value. A non-null call result is not known, so its elvis stays.
fun f(): String = "x"

fun first() {
    val h: String? = run { "x" }
    println(h ?: "n")
}

fun second() {
    val h: String? = "x".let { "y" }
    println(h ?: "n")
}

fun third(c: Boolean) {
    val h: String? = if (c) "a" else "b"
    println(h ?: "n")
}

fun fourth(c: Boolean) {
    val h: String? = run { if (c) "a" else "b" }
    println(h ?: "n")
}

fun fifth() {
    val h: String? = run { "x" }
    println(h?.length ?: -1)
    println(h!!)
    println(h)
}

fun sixth() {
    val h: String? = run { f() }
    println(h ?: "n")
}

fun main() {
    first()
    second()
    third(true)
    fourth(false)
    fifth()
    sixth()
}
