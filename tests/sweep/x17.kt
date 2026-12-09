sealed interface Expr
data class Num(val v: Int) : Expr
data class Add(val l: Expr, val r: Expr) : Expr
data class Mul(val l: Expr, val r: Expr) : Expr
fun eval(e: Expr): Int = when (e) { is Num -> e.v; is Add -> eval(e.l) + eval(e.r); is Mul -> eval(e.l) * eval(e.r) }
fun main() { println(eval(Add(Num(2), Mul(Num(3), Num(4))))) }
