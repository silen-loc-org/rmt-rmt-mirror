fun ai(n: Int) = Integer.valueOf(n)

fun let1(n: Int): Int = ai(n).let { it + 1 }

fun also1(n: Int): Int {
    ai(n).also { }
    return 1
}

fun main() {
    println(let1(4))
    println(also1(4))
}
