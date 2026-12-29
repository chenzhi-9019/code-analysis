final class Parcel {
    int kilos, distance, surcharge;
}

final class Pricing {
    int fee;
    int quote(Parcel parcel) {
        return this.fee + parcel.kilos * parcel.distance + parcel.surcharge;
    }
}
