inline fun myInl(f: () -> Unit) { f() }
inline fun myB(f: () -> Unit) {
    f()
}
inline fun emp(f: () -> Unit) { }

fun c1(n: Int): Int { myInl { }; return 9 }
fun c2(n: Int): Int { myInl { println(n) }; return 9 }
fun c3(n: Int): Int {
    myInl { }
    return 9
}
fun c4(n: Int): Int { myInl { }; println(n); return 10 }
fun c5(n: Int): Int { myB { }; return 11 }
fun c6(n: Int): Int { emp { }; return 12 }
fun c7(n: Int) { myInl { }; println(n) }
fun c8(n: Int): Int { myInl { }; val x = n + 3; return x }

fun main() {
    println(c1(1)); println(c2(2)); println(c3(3)); println(c4(4)); println(c5(5))
    println(c6(6)); c7(7); println(c8(8))
}
