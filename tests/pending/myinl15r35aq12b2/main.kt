inline fun myInl(f: () -> Unit) { f() }
fun a10(n: Int): Int { myInl { }; return 9 }
fun a11(n: Int): Int { myInl { }; println(n); return 10 }

fun main() {
    println(a10(10)); println(a11(11))
}
