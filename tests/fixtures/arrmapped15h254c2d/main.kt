annotation class Mark

@Mark
class Plain

fun annotationsOf(c: Class<*>): Array<Annotation> = c.annotations

fun countAnnotations(a: Array<Annotation>): Int = a.size

fun main() {
    val stored = annotationsOf(Plain::class.java)
    println(stored.size)
    println(countAnnotations(stored))
    val nulls = arrayOfNulls<Annotation>(2)
    println(nulls.size)
    val anys: Array<Any> = arrayOf(1, "a")
    println(anys.size)
    val chars: Array<CharSequence> = arrayOf("x", "yz")
    println(chars.size)
    val nested: Array<Array<Annotation>> = arrayOf(stored)
    println(nested.size)
    println(Plain::class.java.annotations.size)
}
