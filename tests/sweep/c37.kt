// Shape areas with Result chains and an interface with a default property, using generic bounds and a class of extension functions.
interface HasArea {
    fun area(): Double
    val label: String
        get() = "shape(${"%.1f".format(area())})"
}

data class Circle(val r: Double) : HasArea {
    init {
        require(r > 0) { "radius must be positive" }
    }

    override fun area(): Double = Math.PI * r * r
}

data class Tri(val a: Double, val b: Double, val c: Double) : HasArea {
    init {
        require(a + b > c && a + c > b && b + c > a) { "not a triangle" }
    }

    override fun area(): Double {
        val s = (a + b + c) / 2
        return Math.sqrt(s * (s - a) * (s - b) * (s - c))
    }

    override val label: String = "tri"
}

fun <T : HasArea> List<T>.largest(): T? = maxByOrNull { it.area() }

fun <T : HasArea> List<T>.totalArea(): Double = sumOf { it.area() }

fun makeCircle(text: String): Result<Circle> = runCatching {
    Circle(text.toDouble())
}

fun makeTri(text: String): Result<Tri> = runCatching {
    val (a, b, c) = text.split(',').map { it.trim().toDouble() }
    Tri(a, b, c)
}

fun main() {
    val circles = listOf("1", "2.5", "-4", "abc").map { makeCircle(it) }
    circles.forEach { r ->
        println(r.fold({ "circle ${it.label}" }, { "error: ${it.message}" }))
    }
    val good = circles.mapNotNull { it.getOrNull() }
    println(good.largest())
    println("total=%.4f".format(good.totalArea()))

    val tris = listOf("3,4,5", "1,1,5", "2, 2, 3").map { makeTri(it) }
    println(tris.map { it.isSuccess })
    val okTris = tris.mapNotNull { it.getOrNull() }
    println(okTris.map { it.label })
    println(okTris.largest()?.area()?.toInt())

    val mixed: List<HasArea> = good + okTris
    println(mixed.size)
    println(mixed.map { it.label }.distinct())
    println(mixed.count { it is Circle })
    println("%.2f".format(mixed.totalArea()))

    val chain = makeCircle("3").map { it.r * 2 }.mapCatching { if (it > 5) error("big $it") else it }
    println(chain.exceptionOrNull()?.message)
    println(makeCircle("2").getOrThrow().area().toLong())
    println(Circle(1.0) == Circle(1.0))
    println(Circle(1.0).copy(r = 2.0).area() > Circle(1.0).area())
    println(Tri(3.0, 4.0, 5.0).area())
    println(runCatching { Tri(1.0, 2.0, 9.0) }.exceptionOrNull()?.message)
    println(listOf(Circle(0.5), Circle(0.25)).sortedBy { it.area() }.first().r)
}
