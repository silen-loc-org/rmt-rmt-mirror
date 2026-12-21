annotation class Mark

@Mark
class Plain

class Box(val items: Array<Annotation>) {
    var nested: Array<Array<Annotation>> = arrayOf(items)
}

fun mk(a: Annotation): Array<Annotation> = arrayOf(a)

fun empty(): Array<Annotation> = emptyArray()

fun sized(n: Int): Array<Annotation?> = arrayOfNulls(n)

fun viaVararg(vararg xs: Annotation): Int = xs.size

fun castIt(x: Any): Array<Annotation> = x as Array<Annotation>

fun anyNullable(): Array<Any?> = arrayOfNulls(3)

fun throwables(): Array<Throwable> = arrayOf(RuntimeException("a"), IllegalStateException("b"))

fun numbers(): Array<Number> = arrayOf(1, 2.5)

fun comparables(): Array<Comparable<*>> = arrayOf("a", 1)

fun enums(): Array<Enum<*>> = arrayOf(java.util.concurrent.TimeUnit.DAYS)

fun cs(): Array<CharSequence> = Array(2) { "q$it" }

fun gen(xs: List<Array<Annotation>>): List<Array<Annotation>> = xs

fun <T : Annotation> firsts(xs: Array<T>): T = xs[0]

fun main() {
    val a = mk(Plain::class.java.annotations[0])
    println(a.size)
    println(empty().size)
    println(sized(4).size)
    println(viaVararg(*a))
    println(castIt(a).size)
    println(anyNullable().size)
    println(throwables().size)
    println(numbers().size)
    println(comparables().size)
    println(enums().size)
    println(cs().size)
    val b: Array<Array<Annotation>> = Array(2) { a }
    println(b.size)
    val d: Array<Annotation> = Plain::class.java.annotations
    println(d.size)
    println(d[0] == d[0])
    val box = Box(d)
    println(box.items.size)
    println(box.nested.size)
    println(gen(listOf(box.items)).size)
    println(firsts(box.items).annotationClass.simpleName)
    println(Plain::class.java.annotations.size)
    println("ok")
}
