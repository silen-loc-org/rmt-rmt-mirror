// Array literal arguments: each literal's temporary is freed once the array is on the stack, so the next one takes its slot.
fun <T> interleave(a: Array<T>, b: Array<T>): Int = a.size + b.size

fun <T : Comparable<T>> largest(a: Array<T>): T? = if (a.isEmpty()) null else a[0]

fun main() {
    println(interleave(arrayOf(1, 2), arrayOf(10, 20, 30)))
    println(largest(arrayOf<Long>()))
    println(largest(arrayOf("b", "a")))
}
