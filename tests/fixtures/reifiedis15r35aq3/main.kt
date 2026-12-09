inline fun <reified R> isR(x: Any?) = x is R

inline fun <reified R> asR(x: Any?) = x as R

inline fun <reified R> asOrNull(x: Any?) = x as? R

fun check(a: Any?, s: String?) {
    println(isR<String>(a))
    println(isR<Int>(a))
    println(isR<String?>(s))
    println(asR<String>(a))
    println(asOrNull<Int>(a))
}

fun main() {
    check("a", null)
}
