// Row 15u39a2: a value class with a member function (`value class Sku` of c01): refused by the backend.
@JvmInline
value class Sku(val code: String) {
    fun shout(): String = code.uppercase()
}

fun main() {
    println(Sku("ab").shout())
}
