fun add2(x: Long): Long = x + 2
fun sub2(x: Long): Long = x - 2
fun mul2(x: Long): Long = x * 2
fun div2(x: Long): Long = x / 2
fun rem2(x: Long): Long = x % 2
fun addNeg(x: Long): Long = x + -2
fun subNeg(x: Long): Long = x - (-2)
fun mulBig(x: Long): Long = x * 100000
fun divBig(x: Long): Long = x / 100000
fun add0(x: Long): Long = x + 0
fun add1(x: Long): Long = x + 1
fun sub1(x: Long): Long = x - 1
fun mulM1(x: Long): Long = x * -1
fun add5(x: Long): Long = x + 5
fun add127(x: Long): Long = x + 127
fun add128(x: Long): Long = x + 128
fun add40000(x: Long): Long = x + 40000
fun plusLong(x: Long): Long = x + 2L
fun plusPrefix(x: Long): Long = 2 + x
fun timesPrefix(x: Long): Long = 2 * x
fun andMask(x: Long): Long = x and 3
fun shifted(x: Long): Long = x shl 2
fun compare2(x: Long): Boolean = x > 2
fun compareLeft(x: Long): Boolean = 2 < x
fun compareLeftNeg(x: Long): Boolean = -2 < x
fun compareLeft1(x: Long): Boolean = 1 < x
fun compareLeft0(x: Long): Boolean = 0 <= x
fun compareBig(x: Long): Boolean = 100000 < x
fun compareDouble(x: Double): Boolean = x < 2
fun compareDoubleLeft(x: Double): Boolean = 2 < x
fun compareDoubleNeg(x: Double): Boolean = -2 < x
fun compareDoubleBig(x: Double): Boolean = 100000 < x
fun compareFloat(x: Float): Boolean = x < 2
fun compareFloatLeft(x: Float): Boolean = 2 < x
fun compareFloatBig(x: Float): Boolean = x > 100000
fun arithDouble(x: Double): Double = x + 2
fun arithFloat(x: Float): Float = x * 2
fun assignAdd(x: Long): Long { var y = x; y += 2; return y }
fun mixed(x: Long, n: Int): Long = x + n + 2

fun main() {
    println(add2(1) + sub2(1) + mul2(1) + div2(9) + rem2(9))
    println(addNeg(1) + subNeg(1) + mulBig(2) + divBig(300000))
    println(add0(4) + add1(4) + sub1(4) + mulM1(4) + add5(4) + add127(4) + add128(4) + add40000(4))
    println(plusLong(1) + plusPrefix(1) + timesPrefix(1) + andMask(7) + shifted(1))
    println(compare2(3) && compareLeft(3) && compareLeftNeg(3) && compareLeft1(3) && compareLeft0(3))
    println(compareBig(100001) || compareDouble(1.5) || compareDoubleLeft(3.0) || compareDoubleNeg(-3.0))
    println(compareDoubleBig(100001.0) || compareFloat(1.5f) || compareFloatLeft(3f) || compareFloatBig(100001f))
    println(arithDouble(1.5) + arithFloat(1.5f) + assignAdd(1) + mixed(1, 2))
}
