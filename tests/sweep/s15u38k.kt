// Double.equals of constants: IEEE bits, so -0.0 and 0.0 differ and NaN equals NaN.
fun main() {
    println((-0.0).equals(0.0))
    println(0.0.equals(-0.0))
    println(Double.NaN.equals(Double.NaN))
    println(1.5.equals(1.5))
    println(0.0.equals(0.0))
    println((0.1 + 0.2).equals(0.3))
}
