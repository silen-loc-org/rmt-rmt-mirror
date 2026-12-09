fun show(s: String) { println(s) }
fun p1(n: Int) {
    print(when {
        n == 1 -> "a"
        else -> "b"
    })
}
fun p2(n: Int) { print(when { n == 1 -> "a"; else -> "b" }) }
fun p3(n: Int) { print(when {
        n == 1 -> "a"
        else -> "b" }) }
fun u1(n: Int) {
    show(when {
        n == 1 -> "a"
        else -> "b"
    })
}
fun u2(n: Int) { show(when { n == 1 -> "a"; else -> "b" }) }
fun u3(n: Int) { show(when { n == 1 -> "a"
        else -> "b" }) }
fun s1(n: Int, sb: StringBuilder) {
    sb.append(when {
        n == 1 -> "a"
        else -> "b"
    })
}
fun s2(n: Int, sb: StringBuilder) { sb.append(when { n == 1 -> "a"; else -> "b" }) }
fun main() {
    p1(1); p2(1); p3(2); u1(1); u2(2); u3(1)
    val sb = StringBuilder(); s1(1, sb); s2(2, sb); println(sb)
}
