class Matrix2(val a: Int, val b: Int, val c: Int, val d: Int) { operator fun times(o: Matrix2) = Matrix2(a*o.a + b*o.c, a*o.b + b*o.d, c*o.a + d*o.c, c*o.b + d*o.d); override fun toString() = "[$a $b; $c $d]" }
fun main() { var m = Matrix2(1, 1, 1, 0); var r = Matrix2(1, 0, 0, 1); repeat(10) { r = r * m }; println(r) }
