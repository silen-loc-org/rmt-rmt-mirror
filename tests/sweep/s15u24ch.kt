inline fun <reified R> List<Any?>.filterIs(): List<R> = filterIsInstance<R>()

inline fun <reified T> Any?.isA() = this is T

inline fun <reified T> arr(n: Int) = arrayOfNulls<T>(n)

inline fun <reified T> nameOf(): String = T::class.java.simpleName

inline fun <reified R> List<Any?>.filterTwice(): List<R> = filterIs<R>().filterIs<R>()

fun main() {
    val mixed: List<Any?> = listOf(1, "two", 3.0, null, "five", 6)
    println(mixed.filterIs<String>())
    val ints = mixed.filterIs<Int>()
    println(ints.sum())
    println(mixed.filterIs<Double>())
    println(mixed.filterTwice<Int>())
    println("x".isA<String>())
    println(1.isA<String>())
    println(2.5.isA<Number>())
    val a = arr<String>(2)
    println(a.size)
    println(nameOf<Int>())
    println(nameOf<String>())
}
