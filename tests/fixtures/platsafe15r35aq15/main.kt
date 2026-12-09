fun ai(n: Int) = Integer.valueOf(n)

fun al(n: Long) = java.lang.Long.valueOf(n)

fun str(n: Int): String? = ai(n)?.toString()

fun plus(n: Int): Int? = ai(n)?.plus(1)

fun lstr(n: Long): String? = al(n)?.toString()

fun len(n: Int): Int? = ai(n)?.toString()?.length

fun tolong(n: Int): Long? = ai(n)?.toLong()

fun main() {
    println(str(4))
    println(plus(4))
    println(lstr(4L))
    println(len(4))
    println(tolong(4))
}
