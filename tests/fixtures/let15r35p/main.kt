fun len(s: String?): Int? = s?.let { it.length }

fun inc(v: Long?): Long? = v?.let { it + 1 }

fun twice(x: Int): Int = x.let { it * 2 }

fun next(v: Long): Long = v.let { it + 1 }

fun half(d: Double): Double = d.let { it / 2.0 }

fun not(b: Boolean): Boolean = b.let { !it }

fun plus(x: Long): Long = x - 1

fun named(s: String): String = s.let { v -> v + "!" }

fun also1(s: String): String = s.also { println(it) }

fun run1(s: String): Int = s.run { length }

fun apply1(sb: StringBuilder): StringBuilder = sb.apply { append("a") }

fun take(s: String): String? = s.takeIf { it.isNotEmpty() }

fun main() {
    println(len("abc"))
    println(len(null))
    println(inc(4L))
    println(twice(3))
    println(next(5L))
    println(half(3.0))
    println(not(true))
    println(plus(9L))
    println(named("a"))
    println(also1("b"))
    println(run1("cc"))
    println(apply1(StringBuilder()))
    println(take(""))
}
