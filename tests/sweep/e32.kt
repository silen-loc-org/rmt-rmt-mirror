// Permission flags: an enum with ordinal-based bit masks, Int bit operations, a value set held in a Long,
// an interface with default methods that combine them, and a when over combinations, all printed.
enum class Perm(val bit: Int) {
    READ(1 shl 0),
    WRITE(1 shl 1),
    EXEC(1 shl 2),
    ADMIN(1 shl 3) {
        override fun implies(): Set<Perm> = setOf(READ, WRITE, EXEC)
    };

    open fun implies(): Set<Perm> = emptySet()

    companion object {
        fun mask(vararg ps: Perm): Int = ps.fold(0) { acc, p -> acc or p.bit }

        fun decode(mask: Int): Set<Perm> = entries.filter { mask and it.bit != 0 }.toSet()
    }
}

interface Grantor {
    val granted: Int

    fun has(p: Perm): Boolean = granted and p.bit != 0

    fun hasAll(vararg ps: Perm): Boolean = ps.all { has(it) }

    fun describe(): String = Perm.decode(granted).map { it.name.lowercase() }.sorted().joinToString("+").ifEmpty { "none" }
}

class User(val name: String, override var granted: Int) : Grantor {
    fun grant(p: Perm): User {
        granted = granted or p.bit
        return this
    }

    fun revoke(p: Perm): User {
        granted = granted and p.bit.inv()
        return this
    }

    override fun describe(): String = "$name:${super.describe()}"
}

class Bits(private var value: Long = 0L) {
    fun set(i: Int): Bits {
        value = value or (1L shl i)
        return this
    }

    fun clear(i: Int): Bits {
        value = value and (1L shl i).inv()
        return this
    }

    fun get(i: Int): Boolean = (value ushr i) and 1L == 1L

    fun count(): Int = java.lang.Long.bitCount(value)

    override fun toString(): String = java.lang.Long.toBinaryString(value).padStart(8, '0').takeLast(8)
}

fun levelOf(mask: Int): String = when (mask and 0b111) {
    0b000 -> "none"
    0b001 -> "read-only"
    0b011 -> "editor"
    0b111 -> "full"
    else -> "custom(${Integer.toBinaryString(mask and 0b111)})"
}

fun main() {
    val full = Perm.mask(*Perm.entries.toTypedArray())
    println("full=$full bin=${Integer.toBinaryString(full)}")
    println(Perm.mask(Perm.READ, Perm.EXEC))
    println(Perm.decode(5))
    println(Perm.ADMIN.implies().map { it.name })
    println(Perm.READ.implies())
    val alice = User("alice", Perm.mask(Perm.READ))
    println(alice.describe())
    alice.grant(Perm.WRITE).grant(Perm.ADMIN)
    println(alice.describe())
    println(alice.hasAll(Perm.READ, Perm.WRITE))
    println(alice.revoke(Perm.ADMIN).revoke(Perm.EXEC).describe())
    println(alice.has(Perm.ADMIN))
    println(levelOf(alice.granted))
    println(levelOf(Perm.mask(Perm.READ, Perm.WRITE)))
    println(levelOf(Perm.mask(Perm.EXEC)))
    println(levelOf(0))
    val b = Bits().set(0).set(3).set(63)
    println(b)
    println(b.get(3).toString() + " " + b.get(4).toString() + " " + b.count())
    println(b.clear(0).count())
    println(-1 ushr 28)
    println((-8) shr 1)
    println(0x7F xor 0x0F)
    println(Long.MIN_VALUE ushr 60)
}
