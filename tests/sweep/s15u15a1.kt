// Row 15u15a: `PI * 2` folds as kotlinc folds a library `const val` (`kotlin.math.PI`, a `ConstantValue` of its facade).
import kotlin.math.PI
fun main() {
    println(PI * 2)
    println(2 * PI)
    println(PI + 1)
    val d = PI * 2
    println(d)
}
