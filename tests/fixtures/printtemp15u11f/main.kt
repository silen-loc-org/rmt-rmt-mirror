fun id(s: String): String = s

fun lit(a: Int) { print("x"); println("y") }
fun tmpl(x: Int) { print("$x=$x ") }
fun tmplLoop(n: Int) { for (i in 0 until n) print("$i ") }
fun tmplAfter(n: Int) { print("a"); print("b$n") }
fun call(s: String) { print(s.uppercase()) }
fun intLocal(n: Int) { val k = n + 1; print(k) }
fun intCall(s: String) { print(s.length) }
fun longLocal(n: Long) { print(n) }
fun dbl(d: Double) { print(d) }
fun chr(c: Char) { print(c) }
fun bool(b: Boolean) { print(b) }
fun concat(s: String) { print("a" + s) }
fun strParam(s: String) { print(s) }
fun loopLit(n: Int) { for (i in 0 until n) { print(" "); print(i) } }
fun idCall(s: String, n: Int) { print(id(s)); println(id(s)) }
fun trimmed(s: String) { print(s.trim()); println(s.trim()) }
fun nullable(s: String?) { print(s); println(s) }
fun local(s: String) { val t = s + "!"; print(t); println(t) }
fun intConcat(n: Int) { print("v=" + n); println(n.toString()) }
fun loopCall(n: Int) { for (i in 0 until n) { print("i"); println(i) } }
fun arith(n: Int) { print(n + 1); print(n.toString()) }
fun charConcat(c: Char) { print("" + c) }
fun withId(s: String) { print(id(s) + "z") }

fun main() {
    lit(1); tmpl(2); tmplLoop(3); tmplAfter(4); call("q"); intLocal(1); intCall("abc")
    longLocal(3L); dbl(1.5); chr('c'); bool(true); concat("k"); strParam("s"); loopLit(2)
    idCall("s", 1); trimmed(" t "); nullable("x"); nullable(null); local("s"); intConcat(1)
    loopCall(2); arith(3); charConcat('c'); withId("s")
    more()
}

fun shortArg(x: Short) { print(x); println(x) }
fun byteArg(x: Byte) { print(x); println(x) }
fun floatArg(x: Float) { print(x); print(x * 2f) }
fun chars(cs: CharArray, n: CharArray?) { print(cs); println(cs); print(n); println(n) }
fun boxed(n: Int?) { print(n); println(n) }
fun more() {
    shortArg(2)
    byteArg(3)
    floatArg(1.5f)
    chars(charArrayOf('a', 'b'), null)
    boxed(null)
    boxed(7)
}
