fun afterCall() { println(1); for (c in 1..3) print(c); println() }
fun afterDecl() { var x = 1; for (c in 1..3) x += c; println(x) }
fun afterAssign() { var x = 0; x = 2; for (c in 1..3) print(c); println(x) }
fun afterStep() { println(1); for (ch in 'a'..'e' step 2) print(ch); println() }
fun afterNested() { println(2); for (c in 1..2) for (d in 1..2) print(c + d); println() }
fun main() { afterCall(); afterDecl(); afterAssign(); afterStep(); afterNested() }
