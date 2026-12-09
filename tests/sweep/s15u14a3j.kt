fun a1() {
    "abc".let { }
    val s = "y"
    println(s)
}
fun a2() {
    "abc".also { }
    val s = "y"
    println(s)
}
fun a3() {
    val s = "y"
    "abc".let { }
    println(s)
}
fun a4() {
    println(1)
    "abc".let { }
}
fun b1() { "abc".let { } }
fun b2() { "abc".let { }; println("x") }
fun b3() { "abc".let { }; val s = 1 }
fun b4() { println(1); "abc".let { } }
fun b5() { println(1); "abc".let { }; println(2) }
fun b6(p: String) { "abc".let { }; println(p) }
fun b7(p: String) { "abc".let { }; val s = p }
fun b8() { val k = 5; "abc".let { } }
fun b9() { "abc".let { }; "x".let { } }
fun b10() { "abc".let { }; val s = "y"; "x".let { } }
fun b11() { val k = 5; println(k); "abc".let { } }
fun b12() { "abc".let { }; val s = "y"; println(s) }
fun main() {
    a1(); a2(); a3(); a4()
    b1(); b2(); b3(); b4(); b5(); b6("p"); b7("q"); b8(); b9(); b10(); b11(); b12()
}
