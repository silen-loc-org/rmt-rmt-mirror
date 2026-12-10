// Generic extension properties: the getter declares the type parameter (Signature and metadata), bounded or not.
val <T> List<T>.middle: T? get() = if (isEmpty()) null else this[size / 2]

val <T : Comparable<T>> List<T>.smallest: T get() = sorted()[0]

val <K, V> Map<K, V>.firstValue: V? get() = values.firstOrNull()

fun main() {
    println(listOf(5, 6, 7, 8).middle)
    println(emptyList<String>().middle)
    println(listOf("pear", "apple").smallest)
    println(mapOf("a" to 1, "b" to 2).firstValue)
}
