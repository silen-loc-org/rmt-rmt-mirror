// `is A, is B ->` on a subject smart casts it to the common supertype: returning the subject
// (`Expr`) writes no cast; a single `is` branch returns its subject as its target class.
sealed interface Expr

data class Num(val v: Int) : Expr

data class Var(val name: String) : Expr

data class Add(val l: Expr, val r: Expr) : Expr

fun keepLeaf(e: Expr): Expr = when (e) {
    is Num, is Var -> e
    else -> Num(0)
}

fun leafName(e: Expr): String = when (e) {
    is Num, is Var -> "leaf"
    is Add -> "add"
}

fun main() {
    println(leafName(Var("x")))
    println(leafName(Num(1)))
    println(keepLeaf(Var("x")))
    println(keepLeaf(Num(2)))
    println(keepLeaf(Add(Num(1), Num(2))))
}
