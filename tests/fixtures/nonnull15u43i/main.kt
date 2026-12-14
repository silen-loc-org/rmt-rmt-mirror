// Row 15u43i: a `val` of a nullable `Int` initialized with a non-null `Int` value (not a literal) keeps the primitive
// local, and `x!!` on it is no check (sweep `s15s4i2` `bangLocal`).
fun bangLocal() {
    val n: Int = 3
    val x: Int? = n
    println(x!!)
}

fun main() {
    bangLocal()
}
