// Row 15u34h: a `for` on the line of the statement before it writes its line again after a call, and
// does not after a declaration or an assignment.
fun afterCall() { println(1); for (c in 1..3) print(c); println() }
fun afterDecl() { var x = 1; for (c in 1..3) x += c; println(x) }
fun afterAssign() { var x = 0; x = 2; for (c in 1..3) print(c); println(x) }
fun afterStep() { println(1); for (ch in 'a'..'e' step 2) print(ch); println() }
fun main() {
    afterCall()
    afterDecl()
    afterAssign()
    afterStep()
}
