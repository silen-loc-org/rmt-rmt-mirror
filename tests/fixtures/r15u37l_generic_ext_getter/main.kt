// A generic extension property's type parameter is declared on its getter, which has a generic Signature.
val <T> List<T>.middle: T? get() = if (isEmpty()) null else this[size / 2]

val <T> List<T>.first2: T get() = this[0]

fun main() {
    println(listOf(5, 6, 7, 8).middle)
    println(emptyList<String>().middle)
    println(listOf("a", "b").first2)
}
