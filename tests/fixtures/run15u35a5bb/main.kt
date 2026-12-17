// Inline run and let returning null, then an elvis or a safe call on the val: kotlinc folds the null tests.
fun first() {
    val h: String? = run { null }
    println(h ?: "n")
}

fun second(c: Boolean) {
    val h: String? = run { if (c) null else null }
    println(h ?: "n")
}

fun third() {
    val h: String? = "x".let { null }
    println(h ?: "n")
}

fun fourth() {
    val h: String? = run { null }
    println(h?.length ?: -1)
    println(h ?: "m")
}

fun fifth() {
    val h: String? = run { null }
    println(h)
}

fun main() {
    first()
    second(true)
    third()
    fourth()
    fifth()
}
