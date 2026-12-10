// Double math in a small physics model: sqrt, pow, rounding, NaN checks, and toInt on boundary values.
data class Body(val mass: Double, val x: Double, val y: Double, val vx: Double, val vy: Double)

fun distance(a: Body, b: Body): Double {
    val dx = a.x - b.x
    val dy = a.y - b.y
    return Math.sqrt(dx * dx + dy * dy)
}

fun energy(bodies: List<Body>): Double =
    bodies.sumOf { 0.5 * it.mass * (it.vx * it.vx + it.vy * it.vy) }

fun step(bodies: List<Body>, dt: Double): List<Body> = bodies.map { b ->
    var ax = 0.0
    var ay = 0.0
    for (o in bodies) {
        if (o === b) continue
        val d = distance(b, o).coerceAtLeast(0.5)
        val f = o.mass / Math.pow(d, 2.0)
        ax += f * (o.x - b.x) / d
        ay += f * (o.y - b.y) / d
    }
    val nvx = b.vx + ax * dt
    val nvy = b.vy + ay * dt
    b.copy(x = b.x + nvx * dt, y = b.y + nvy * dt, vx = nvx, vy = nvy)
}

fun roundHalf(x: Double, digits: Int): Double {
    val f = Math.pow(10.0, digits.toDouble())
    return Math.floor(x * f + 0.5) / f
}

fun main() {
    var bodies = listOf(
        Body(10.0, 0.0, 0.0, 0.0, 0.0),
        Body(1.0, 3.0, 4.0, 0.0, 0.0),
        Body(2.0, -6.0, 0.0, 0.0, 0.0)
    )
    println(distance(bodies[0], bodies[1]))
    println(roundHalf(distance(bodies[1], bodies[2]), 3))
    println("e0=${energy(bodies)}")

    repeat(5) { bodies = step(bodies, 0.01) }
    for ((i, b) in bodies.withIndex()) {
        println("body$i x=${roundHalf(b.x, 4)} y=${roundHalf(b.y, 4)}")
    }
    println("e5=${"%.6f".format(energy(bodies))}")

    val zero = 0.0 / 0.0
    println(zero.isNaN())
    println(zero == zero)
    println(Double.POSITIVE_INFINITY.toInt() == Int.MAX_VALUE)
    println(Double.NaN.toInt())
    println((-0.0).equals(0.0))
    println(Math.sqrt(-1.0).isNaN())
    println(Math.max(-0.0, 0.0))
    println(1e20.toLong())
    println(Math.floorDiv(-7, 2))
    println(Math.pow(2.0, 0.5) * Math.pow(2.0, 0.5))
    println(Math.ulp(1.0) > 0.0)
    println(Math.signum(-4.5))
    println(Math.toDegrees(Math.PI))
    println(0.1 + 0.2 == 0.3)
    println(kotlin.math.abs(-2.75).toString())
    println(listOf(1.5, 2.5, -0.5).map { Math.round(it) })
    println(roundHalf(2.675, 2))
}
