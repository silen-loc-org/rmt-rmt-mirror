import kotlin.properties.Delegates
import kotlin.reflect.KProperty

class MapDelegate<T>(private val map: MutableMap<String, Any?>, private val key: String, private val default: T) {
    @Suppress("UNCHECKED_CAST")
    operator fun getValue(thisRef: Any?, property: KProperty<*>): T =
        if (map.containsKey(key)) map[key] as T else default

    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: T) {
        map[key] = value
        log += "${property.name}=$value"
    }

    companion object {
        val log = mutableListOf<String>()
    }
}

fun MutableMap<String, Any?>.delegateString(key: String, default: String) = MapDelegate(this, key, default)

fun MutableMap<String, Any?>.delegateInt(key: String, default: Int) = MapDelegate(this, key, default)

fun MutableMap<String, Any?>.delegateNullable(key: String) = MapDelegate<String?>(this, key, null)

class Settings(store: MutableMap<String, Any?>) {
    var theme: String by store.delegateString("theme", "light")
    var volume: Int by store.delegateInt("volume", 5)
    var nickname: String? by store.delegateNullable("nick")
}

class Account {
    var balance: Long by Delegates.vetoable(0L) { _, old, new ->
        val ok = new >= 0
        println("veto $old -> $new: ${if (ok) "accept" else "reject"}")
        ok
    }

    var status: String by Delegates.observable("new") { prop, old, new ->
        println("${prop.name}: $old -> $new")
    }

    var lastSeen: Int? by Delegates.observable(null) { _, _, new ->
        if (new != null && new > 100) println("big $new")
    }
}

class Config {
    private val values = HashMap<String, String>()

    val port: Int by lazy { values["port"]?.toInt() ?: 8080 }

    var mode: String = "dev"
        set(value) {
            field = value.lowercase()
            println("mode set to $field")
        }

    fun put(k: String, v: String) {
        values[k] = v
    }
}

class Tally {
    var count: Int = 0
        private set

    var history: List<Int> = emptyList()
        private set

    fun inc(by: Int) {
        history = history + count
        count += by
    }
}

fun main() {
    val raw = mutableMapOf<String, Any?>("volume" to 7)
    val s = Settings(raw)
    println(s.theme)
    println(s.volume)
    s.theme = "dark"
    s.volume = s.volume + 1
    println(s.nickname)
    s.nickname = "rey"
    println(s.nickname)
    println(raw)
    println(MapDelegate.log)
    s.nickname = null
    println(raw["nick"])

    val acc = Account()
    acc.balance = 50
    acc.balance = -5
    acc.balance += 25
    println(acc.balance)
    acc.status = "open"
    acc.status = "open"
    acc.status = "closed"
    println(acc.status)
    acc.lastSeen = 42
    acc.lastSeen = 500
    acc.lastSeen = null
    println(acc.lastSeen)

    val cfg = Config()
    println(cfg.port)
    cfg.put("port", "9000")
    println(cfg.port)
    cfg.mode = "PROD"
    println(cfg.mode)

    val t = Tally()
    t.inc(2)
    t.inc(3)
    t.inc(10)
    println("${t.count} ${t.history}")
}
